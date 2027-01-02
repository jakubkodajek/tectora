//! Every building of a project with its dormers, chimneys and windows,
//! joined into one roof.

use std::collections::BTreeMap;

// A difference counts as within a tolerance where it is no more than
// the tolerance and `SURFACE_EPS` (MODEL-018): typed to the
// tolerance, every pose answers alike.
use geo::{Distance, Euclidean};
use tectora_roof::predicates::{DRAWN_EPS, SURFACE_EPS};
use tectora_roof::{
    Block, BlockKind, Building, FaceCut, FromAbove, Joined, Joiner, LineKind as K, NearLevel,
    Piece, Roof, RoofError, V2, Wall, WindowPlan, plan_box,
};

use crate::check::same_place::on_plans;
use crate::check::{self, RoofWarning, WarningKind, clip};
use crate::geom::Point2;
use crate::model::{Project, RoofPart};
use crate::result::{Opening, OpeningKind, RoofFace, RoofGeometry, WindowCut};

use super::dormer::{
    Host, KEEP_EPS, SIDE_PROBE, SNAP_EPS, STRETCH_EPS, dormer_part, dormer_reach, host_probe,
    inside_plan, kept_in, named_wall, piece_plane, wall_plane,
};
use super::lines::{JOIN_EPS, ROOF_EPS, whole_and_drawn};
use super::near_level::{self, TOLD_BELOW};
use super::outlines::{
    LOST_NEAR, OUTLINE_EPS, Outlines, hidden_under, merged, outlines_of, plan_lost, plan_overlay,
    plan_union, seamless, seamless_plans, upright_under,
};
use super::part::clad_gables;
use super::walls::{
    Alone, Place, building_roof, kernel_roof, kernel_walls, layer_left_out, left_out, line_out,
    wall_under,
};
use super::{GABLE_EPS, Gap, MARKER_EPS, OffRoof, OwnError, say};
use tectora_roof::dormer_ends::{
    Raised, Roofs, Solid, Under, Wall3, above_roof, against_faces, ends_on_host, face_ends_on_host,
    face_reach, facing_ends_as_gutters, on_walls, shared_stretch, whole_lines,
};

/// The roof and its plan every face of a building has, by part and face.
type Shares = BTreeMap<(usize, usize), (f64, f64)>;

// A face of a dormer that is narrower than drawn between its end on
// the host and its other sides is not built (MODEL-018), and no line
// runs where it ends; but its end is still the dormer's end as drawn,
// under which the upright face stands (MODEL-020): by dormer, the
// face and its ends on the host.
type Narrow = (usize, Vec<[f64; 3]>, Vec<([f64; 3], [f64; 3])>);

/// Every dormer as the join takes it.
struct Dormers {
    /// Its closed walls.
    walls: Vec<Vec<Wall>>,
    /// Its closed walls as a part, and whether it was turned.
    parts: Vec<(RoofPart, bool)>,
    /// Its roof alone.
    roofs: Vec<Roof>,
    /// The building it stands on and the plane of the roof under it.
    hosts: Vec<Host>,
    /// How wide it stands beside its building, without roof there.
    beside: Vec<f64>,
}

/// The project with its buildings and dormers, as the stages after the
/// joins read it.
#[derive(Clone, Copy)]
struct Scene<'a> {
    project: &'a Project,
    /// Every building's walls, and whether they were turned.
    walls: &'a [(Vec<Wall>, bool)],
    /// Every building's roof alone.
    roofs: &'a [Roof],
    dormers: &'a Dormers,
}

/// The joins the stages after them read.
#[derive(Clone, Copy)]
struct Joins<'a> {
    /// The buildings joined without objects.
    bare: &'a Joined,
    /// The roof with its dormers and without chimneys and openings.
    with_dormers: &'a Joined,
    /// The roof with all its objects.
    joined: &'a Joined,
    /// Each dormer taken alone: how much of its roof lies above its host
    /// plane and how high.
    by_itself: &'a [(f64, f64)],
}

/// The roofs of several buildings as one (MODEL-018), with their dormers
/// and objects: every face once with the outline it has without the
/// objects and their share deducted on it (MODEL-025), every line where no
/// other building hides it, and the lines where two buildings meet with
/// the first of the two.
pub(super) fn generate_joined(
    project: &Project,
    alone: Option<Alone>,
) -> Result<Result<Vec<RoofGeometry>, OffRoof>, OwnError> {
    let parts = &project.parts;
    let (walls, roofs) = match alone {
        Some((walls, roof)) if parts.len() == 1 => (vec![walls], vec![roof]),
        _ => building_roofs(parts)?,
    };
    let buildings: Vec<Building<'_>> = walls
        .iter()
        .zip(&roofs)
        .map(|((w, _), roof)| Building { walls: w, roof })
        .collect();
    // The buildings joined without dormers and blocks: the roof the
    // dormers find their host on and the first of the joins below, joined
    // once.
    let mut joiner = Joiner::new(&buildings);
    let zero = joiner.join(&[], &[]);
    let bare = if project.dormers.is_empty() {
        None
    } else {
        Some(zero.clone().map_err(OwnError::Roof)?)
    };
    let ds = match dormer_solids(project, &roofs, &bare)? {
        Ok(ds) => ds,
        Err(off) => return Ok(Err(off)),
    };
    let dormers: Vec<tectora_roof::Dormer<'_>> = ds
        .walls
        .iter()
        .zip(&ds.roofs)
        .zip(&ds.hosts)
        .map(|((walls, roof), host)| tectora_roof::Dormer {
            walls,
            roof,
            host: host.plane,
        })
        .collect();
    let outlines = block_outlines(project);
    let blocks: Vec<Block<'_>> = outlines
        .iter()
        .map(|(outline, kind)| Block {
            outline,
            kind: *kind,
        })
        .collect();
    let mut out = vec![RoofGeometry::default(); parts.len()];
    // The buildings joined without objects: the outlines of their faces
    // (which the objects do not cut) and which of them
    // are joined.
    let bare = join_of(&mut joiner, &zero, &dormers[..0], &[])?;
    let mut footprints: Vec<Vec<Point2>> = Vec::new();
    let mut footprint_of: Vec<usize> = Vec::new();
    // What each dormer takes of the buildings' faces left by the dormers
    // before it: the dormers are cut in one after the other, each only
    // into the faces it meets.
    // Per dormer: what it took of each face, and the box of what cut them.
    let mut dormer_took: Vec<(Shares, Option<[f64; 4]>)> = Vec::new();
    let stepped = !dormers.is_empty()
        && step_dormers(
            &mut joiner,
            &dormers,
            &ds.hosts,
            &mut footprints,
            &mut footprint_of,
            &mut dormer_took,
        )?;
    // The roof with its dormers and without chimneys and openings.
    let mut with_dormers = if stepped {
        join_of(&mut joiner, &zero, &dormers[..dormers.len()], &[])?
    } else {
        bare.clone()
    };
    if stepped {
        dormer_strips(&bare, &with_dormers, &mut dormer_took, parts.len());
        for (took, _) in &dormer_took {
            book(&mut out, OpeningKind::Dormer, took);
        }
    }
    if !stepped {
        let mut before = sums(&bare, parts.len());
        for (d, host) in ds.hosts.iter().enumerate() {
            let next = join_of(&mut joiner, &zero, &dormers[..d + 1], &[])?;
            let after = sums(&next, parts.len());
            let took: Shares = before
                .iter()
                .map(|(key, b)| {
                    let a = after.get(key).copied().unwrap_or_default();
                    (*key, (b.0 - a.0, b.1 - a.1))
                })
                .collect();
            book(&mut out, OpeningKind::Dormer, &took);
            // The dormer's plan on the roof: what of the buildings' roof it
            // took away.
            for fp in plan_lost(&with_dormers, &next, parts.len()) {
                footprints.push(fp);
                footprint_of.push(host.part);
            }
            before = after;
            with_dormers = next;
        }
    }
    // Without chimneys and openings the roof is the roof with its
    // dormers, joined above already.
    let joined = if blocks.is_empty() && !joins_again() {
        with_dormers.clone()
    } else {
        join_of(&mut joiner, &zero, &dormers[..dormers.len()], &blocks)?
    };
    // Each dormer taken alone: its roof above its host plane, how much
    // and how high (MODEL-020).
    let by_itself = joiner.dormers_alone(&dormers).map_err(OwnError::Roof)?;
    let block_took = block_shares(&joined, &with_dormers, &blocks);
    book_blocks(&mut out, &blocks, &block_took, &ds.hosts, parts.len());
    let s = Scene {
        project,
        walls: &walls,
        roofs: &roofs,
        dormers: &ds,
    };
    let j = Joins {
        bare: &bare,
        with_dormers: &with_dormers,
        joined: &joined,
        by_itself: &by_itself,
    };
    let outlines = face_outlines(&s, &j, &mut out)?;
    for (fp, k) in footprints.into_iter().zip(footprint_of) {
        out[k].footprints.push(fp);
    }
    dormer_ends(&s, &j, &mut out);
    dormers_above_roof(&s, &j, &mut out);
    windows(&s, &j, &outlines, &mut out);
    clad(&s, &j, &mut out)?;
    joined_with(&s, &j, &mut out);
    gables(&s, &j, &mut out);
    wall_and_dormer_findings(&s, &j, &mut out);
    let as_drawn = |(k, w): (usize, usize)| {
        let turned = walls[k].1;
        (
            k,
            if turned {
                parts[k].edges.len() - 1 - w
            } else {
                w
            },
        )
    };
    let near: Vec<NearLevel> = (joiner.near_level(TOLD_BELOW).map_err(OwnError::Roof)?)
        .into_iter()
        .map(|(walls, gap)| (walls.map(as_drawn), gap))
        .collect();
    say(&mut out, near_level::between(parts, &near));
    // In the result a roof line is whole, wherever the join parted it
    // (MODEL-018, MODEL-025); a whole line no longer than `DRAWN_EPS`
    // (with `SURFACE_EPS`) is no line of the roof as drawn: what the join
    // leaves of a cut at the end of a line that went, there in one pose
    // and not in another.
    for g in &mut out {
        whole_and_drawn(g);
    }
    Ok(Ok(out))
}

#[cfg(test)]
thread_local! {
    /// For tests: a roof without chimneys and openings is joined for them
    /// all the same.
    pub(super) static JOIN_AGAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a test asks for the join that nothing is cut out of.
fn joins_again() -> bool {
    #[cfg(test)]
    let again = JOIN_AGAIN.with(std::cell::Cell::get);
    #[cfg(not(test))]
    let again = false;
    again
}

/// Every building's walls (and whether they were turned) and its roof
/// alone.
#[allow(clippy::type_complexity)]
fn building_roofs(parts: &[RoofPart]) -> Result<(Vec<(Vec<Wall>, bool)>, Vec<Roof>), OwnError> {
    let mut walls = Vec::with_capacity(parts.len());
    let mut roofs = Vec::with_capacity(parts.len());
    for part in parts {
        let (w, reversed) = kernel_walls(part)?;
        roofs.push(building_roof(part, &w, reversed)?);
        walls.push((w, reversed));
    }
    Ok((walls, roofs))
}

// Every dormer: its closed walls, its roof alone, the building it
// stands on and the plane of the roof under it; or the dormers that stand
// beside their building with no roof under them, which are left out
// (MODEL-020).
fn dormer_solids(
    project: &Project,
    roofs: &[Roof],
    bare: &Option<Joined>,
) -> Result<Result<Dormers, OffRoof>, OwnError> {
    let parts = &project.parts;
    let mut dormer_walls = Vec::with_capacity(project.dormers.len());
    // Every dormer's closed walls as a part, and whether it was turned.
    let mut dormer_parts = Vec::with_capacity(project.dormers.len());
    let mut dormer_roofs = Vec::with_capacity(project.dormers.len());
    let mut dormer_hosts: Vec<Host> = Vec::with_capacity(project.dormers.len());
    // How wide each dormer stands beside its building, without roof there.
    let mut dormer_beside: Vec<f64> = Vec::with_capacity(project.dormers.len());
    let mut off = Vec::new();
    for (i, d) in project.dormers.iter().enumerate() {
        let host = dormer_host(d, parts, bare)?;
        let Some(host) = host else {
            off.push(i);
            continue;
        };
        // The dormer's roof ends at the first of where it comes down to
        // its host plane and the eave outline of the building it stands
        // on (MODEL-020): its walls run back behind that outline, and of
        // its roof there stays what lies along its lines up to it; the
        // join keeps of that what lies above the host plane.
        let Some(loops) = roofs.get(host.part).map(|r| {
            std::iter::once(r.outline.as_slice())
                .chain(r.courtyards.iter().map(Vec::as_slice))
                .collect::<Vec<&[V2]>>()
        }) else {
            return Err(OwnError::NotCovered(Gap::DormerNotOverOutline));
        };
        let reach = match dormer_reach(d, &loops) {
            Err(OwnError::NotCovered(Gap::DormerNotOverOutline)) => {
                off.push(i);
                continue;
            }
            reach => reach?,
        };
        dormer_beside.push(reach.beside);
        // Its roof from walls that run back behind all of that; the walls
        // the join takes its solid from closed along the outline where its
        // lines run over the building from the front, else with that gable.
        let behind = dormer_part(d, &reach.back)?;
        let whole = kernel_roof(&kernel_walls(&behind)?.0)?;
        let closed = reach.along.as_ref().and_then(|chain| {
            let part = dormer_part(d, chain).ok()?;
            let (w, reversed) = kernel_walls(&part).ok()?;
            Some((part, w, reversed))
        });
        let (part, w, reversed) = match closed {
            Some(closed) => closed,
            None => {
                let (w, reversed) = kernel_walls(&behind)?;
                (behind, w, reversed)
            }
        };
        // A gable that closes the walls: the last of the part's.
        let last = part.edges.len() - 1;
        let gable = if reversed { 0 } else { last };
        let roof = kept_in(&whole, &reach.keep, gable, d.edges[0].eave_height)?;
        dormer_roofs.push(roof);
        dormer_walls.push(w);
        dormer_parts.push((part, reversed));
        dormer_hosts.push(host);
    }
    if !off.is_empty() {
        return Ok(Err(OffRoof(off)));
    }
    Ok(Ok(Dormers {
        walls: dormer_walls,
        parts: dormer_parts,
        roofs: dormer_roofs,
        hosts: dormer_hosts,
        beside: dormer_beside,
    }))
}

/// The roof plane a dormer stands on: on the wall it names, else (it names
/// none, or none of the buildings') the roof just behind the middle of its
/// first wall with a length, from the buildings joined without dormers.
fn dormer_host(
    d: &crate::model::Dormer,
    parts: &[RoofPart],
    bare: &Option<Joined>,
) -> Result<Option<Host>, OwnError> {
    Ok(match named_wall(parts, d) {
        Some((k, i)) => Some(wall_plane(k, &parts[k], i, d)?),
        None => {
            let seed = host_probe(d);
            // Of the faces there (on their border too: a seed on the
            // eave outline or on a ridge is decided by geometry, not by
            // rounding) the one seen from above, the highest; between
            // two as high (the seed on a ridge, hip or valley) the one
            // under the front, a hair before the seed, else the one a
            // hair behind it.
            let into = (0..d.edges.len())
                .find_map(|i| {
                    let (s, e) = (
                        d.edges[i].start,
                        d.edges.get(i + 1).map_or(d.end, |e| e.start),
                    );
                    ((e.x - s.x).hypot(e.y - s.y) > MARKER_EPS)
                        .then(|| V2::new(-(e.y - s.y), e.x - s.x).unit())
                })
                .flatten()
                .unwrap_or(V2::new(0.0, 0.0));
            // On a ridge, hip or valley: the probe on faces of more than
            // one plane (on their border too, as below). Of those the
            // plane the front faces down (its fall has the larger part
            // along the front's outward square), so that where the job
            // lies, and on which side of the line the probe falls by a
            // fraction of a millimetre, decides nothing; a front that
            // faces down none of them, or down two alike, stands on no one
            // plane and is refused (MODEL-020; decided: the harness job
            // 87665 took the north plane as drawn and the south one
            // turned).
            let on_ridge = host_on_ridge(seed, into, bare);
            if let Some(None) = on_ridge {
                return Err(OwnError::NotCovered(Gap::DormerOnRidge));
            }
            on_ridge
                .flatten()
                .or_else(|| host_at_seed(seed, into, bare))
        }
    })
}

/// The host of a dormer whose probe `seed` lies on a ridge, hip or valley:
/// `None` where the probe is on faces of fewer than two planes as high,
/// `Some(None)` where the front (outward square `into`) faces down none of
/// them alone.
fn host_on_ridge(seed: Option<Point2>, into: V2, bare: &Option<Joined>) -> Option<Option<Host>> {
    seed.and_then(|seed| {
        let at = V2::new(seed.x, seed.y);
        let mut planes: Vec<(usize, [f64; 3])> = Vec::new();
        for p in bare.iter().flat_map(|j| j.pieces.iter()) {
            let n = p.polygon.len();
            crate::work::tick(n);
            let near = inside_plan(&p.polygon, seed)
                || (0..n).any(|i| {
                    let (a, b) = (p.polygon[i], p.polygon[(i + 1) % n]);
                    tectora_roof::predicates::segment_distance(
                        at,
                        V2::new(a[0], a[1]),
                        V2::new(b[0], b[1]),
                    ) <= KEEP_EPS
                });
            let Some(plane) = near.then(|| piece_plane(&p.polygon)).flatten() else {
                continue;
            };
            let z = |q: [f64; 3]| q[0] * at.x + q[1] * at.y + q[2];
            let same = |q: &[f64; 3]| {
                (q[0] - plane[0]).hypot(q[1] - plane[1]) <= 1e-9
                    && (z(*q) - z(plane)).abs()
                        <= DRAWN_EPS * (1.0 + plane[0] * plane[0] + plane[1] * plane[1]).sqrt()
            };
            if !planes.iter().any(|(_, q)| same(q)) {
                planes.push((p.part, plane));
            }
        }
        // Of the faces there the highest: only planes as high
        // as it at the probe are on a ridge with it.
        let height = |q: &[f64; 3]| q[0] * at.x + q[1] * at.y + q[2];
        let top = planes
            .iter()
            .map(|(_, q)| height(q))
            .fold(f64::NEG_INFINITY, f64::max);
        planes.retain(|(_, q)| height(q) >= top - KEEP_EPS);
        if planes.len() < 2 {
            return None;
        }
        // How far each plane falls along the front's outward
        // square, per metre of its fall.
        let down = |q: &[f64; 3]| {
            let g = q[0].hypot(q[1]);
            if g <= 1e-9 {
                0.0
            } else {
                (q[0] * into.x + q[1] * into.y) / g
            }
        };
        let mut by: Vec<(f64, usize, [f64; 3])> =
            planes.iter().map(|&(k, q)| (down(&q), k, q)).collect();
        by.sort_by(|x, y| y.0.total_cmp(&x.0));
        let first = *by.first()?;
        let alike = by.get(1).is_some_and(|second| first.0 - second.0 <= 1e-9);
        Some((first.0 > 1e-9 && !alike).then_some(Host {
            part: first.1,
            plane: first.2,
            stretch: None,
        }))
    })
}

/// The host of a dormer under its probe `seed`: of the faces there the
/// highest; between two as high the one under the front, a hair before the
/// seed, else the one a hair behind it.
fn host_at_seed(seed: Option<Point2>, into: V2, bare: &Option<Joined>) -> Option<Host> {
    seed.and_then(|seed| {
        let at = V2::new(seed.x, seed.y);
        let near = |q: V2| Point2::new(q.x, q.y);
        let (before, behind) = (near(at - into * SIDE_PROBE), near(at + into * SIDE_PROBE));
        let mut best: Option<(f64, u8, Host)> = None;
        for p in bare.iter().flat_map(|j| j.pieces.iter()) {
            let n = p.polygon.len();
            crate::work::tick(n);
            let on = inside_plan(&p.polygon, seed)
                || (0..n).any(|i| {
                    let (a, b) = (p.polygon[i], p.polygon[(i + 1) % n]);
                    tectora_roof::predicates::segment_distance(
                        at,
                        V2::new(a[0], a[1]),
                        V2::new(b[0], b[1]),
                    ) <= KEEP_EPS
                });
            let Some(plane) = on.then(|| piece_plane(&p.polygon)).flatten() else {
                continue;
            };
            let z = plane[0] * at.x + plane[1] * at.y + plane[2];
            let rank = if inside_plan(&p.polygon, before) {
                2
            } else if inside_plan(&p.polygon, behind) {
                1
            } else {
                0
            };
            if best
                .as_ref()
                .is_none_or(|(bz, br, _)| z > bz + KEEP_EPS || (z >= bz - KEEP_EPS && rank > *br))
            {
                best = Some((
                    z,
                    rank,
                    Host {
                        part: p.part,
                        plane,
                        stretch: None,
                    },
                ));
            }
        }
        best.map(|b| b.2)
    })
}

// Chimneys and openings with a plan area (one without is a problem of
// the object, never input for the roof), chimneys first.
fn block_outlines(project: &Project) -> Vec<(Vec<V2>, BlockKind)> {
    project
        .chimneys
        .iter()
        .map(|c| (c, BlockKind::Chimney))
        .chain(
            project
                .roof_openings
                .iter()
                .map(|c| (c, BlockKind::Opening)),
        )
        .filter(|(c, _)| c.has_area())
        .map(|(c, kind)| (c.corners.iter().map(|p| V2::new(p.x, p.y)).collect(), kind))
        .collect()
}

// The roof with the first `count` dormers and, with all of them, the
// chimneys and openings: the objects are booked one dormer at a time
// and the chimneys and openings from the one join that has them all
// (a join per chimney would cost a join for each of up to 500).
fn join_of<'a>(
    joiner: &mut Joiner<'a>,
    zero: &Result<tectora_roof::Joined, RoofError>,
    dormers: &[tectora_roof::Dormer<'a>],
    blocks: &[Block<'_>],
) -> Result<tectora_roof::Joined, OwnError> {
    if dormers.is_empty() && blocks.is_empty() {
        zero.clone()
    } else {
        joiner.join(dormers, blocks)
    }
    .map_err(|e| match e {
        RoofError::NotCovered(what) => OwnError::NotCovered(Gap::Kernel(what)),
        e => OwnError::Roof(e),
    })
}

/// What the faces of the buildings in `j` cover, roof and plan, by face.
fn sums(j: &tectora_roof::Joined, n: usize) -> Shares {
    let mut all = Shares::new();
    for p in j.pieces.iter().filter(|p| p.part < n) {
        let plan: Vec<V2> = p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
        let s = all.entry((p.part, p.face)).or_default();
        s.0 += p.area;
        s.1 += tectora_roof::predicates::signed_area(&plan).abs();
    }
    all
}

/// Books what one kind of object took of the faces with the building each
/// face is of.
fn book(out: &mut [RoofGeometry], kind: OpeningKind, took: &Shares) {
    let mut per_part = vec![(0.0, 0.0); out.len()];
    for (&(part, _), &(area, plan)) in took {
        if area > 0.0 {
            per_part[part].0 += area;
            per_part[part].1 += plan;
        }
    }
    for (geo, (area, plan_area)) in out.iter_mut().zip(per_part) {
        if area > 0.0 {
            geo.openings.push(Opening {
                kind,
                area,
                plan_area,
            });
        }
    }
}

/// Cuts the dormers in one after the other, each only into the faces it
/// meets, and keeps per dormer what it took of each face, the box of what
/// cut them and its plan on the roof.
fn step_dormers<'a>(
    joiner: &mut Joiner<'a>,
    dormers: &[tectora_roof::Dormer<'a>],
    dormer_hosts: &[Host],
    footprints: &mut Vec<Vec<Point2>>,
    footprint_of: &mut Vec<usize>,
    dormer_took: &mut Vec<(Shares, Option<[f64; 4]>)>,
) -> Result<bool, OwnError> {
    // Per face of the buildings: its share and its pieces before the
    // step.
    let mut before: Vec<Option<(f64, f64)>> = Vec::new();
    let mut kept: Vec<Vec<tectora_roof::Piece>> = Vec::new();
    let share = |pieces: &[tectora_roof::Piece]| -> Option<(f64, f64)> {
        let mut s: Option<(f64, f64)> = None;
        for p in pieces {
            let plan: Vec<V2> = p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
            let s = s.get_or_insert_default();
            s.0 += p.area;
            s.1 += tectora_roof::predicates::signed_area(&plan).abs();
        }
        s
    };
    joiner
        .each_dormer(dormers, |k, faces| {
            if k == 0 {
                before = faces.iter().map(|f| share(f.pieces)).collect();
                kept = faces.iter().map(|f| f.pieces.to_vec()).collect();
                return Ok(());
            }
            let mut took = Shares::new();
            let mut lost: Option<[f64; 4]> = None;
            for (i, f) in faces.iter().enumerate() {
                let Some(m) = f.took else {
                    if before[i].is_some() {
                        took.insert((f.part, f.face), (0.0, 0.0));
                    }
                    continue;
                };
                lost = Some(lost.map_or(m, |t| {
                    [
                        t[0].min(m[0]),
                        t[1].min(m[1]),
                        t[2].max(m[2]),
                        t[3].max(m[3]),
                    ]
                }));
                let after = share(f.pieces);
                if let Some(b) = before[i] {
                    let a = after.unwrap_or_default();
                    took.insert((f.part, f.face), (b.0 - a.0, b.1 - a.1));
                }
                before[i] = after;
            }
            dormer_took.push((took, lost));
            // The dormer's plan on the roof: what of the buildings'
            // roof it took away. Only the pieces it cut changed: what
            // they covered and what is left of them covers less by
            // that, less what another face covers there.
            if lost.is_some() {
                for fp in dormer_footprint(faces, &kept, lost) {
                    footprints.push(fp);
                    footprint_of.push(dormer_hosts[k - 1].part);
                }
            }
            for (i, f) in faces.iter().enumerate() {
                if f.took.is_some() {
                    kept[i] = f.pieces.to_vec();
                }
            }
            Ok(())
        })
        .map_err(|e| match e {
            RoofError::NotCovered(what) => OwnError::NotCovered(Gap::Kernel(what)),
            e => OwnError::Roof(e),
        })
}

/// A dormer's plan on the roof: what of the buildings' roof it took away,
/// from the faces after its cut and their pieces before it (`kept`), near
/// the box `lost` of what cut them.
fn dormer_footprint(
    faces: &[FaceCut<'_>],
    kept: &[Vec<Piece>],
    lost: Option<[f64; 4]>,
) -> Vec<Vec<Point2>> {
    let bits = |p: &tectora_roof::Piece| -> Vec<u64> {
        p.polygon.iter().flatten().map(|v| v.to_bits()).collect()
    };
    let mut gone: Vec<&[[f64; 3]]> = Vec::new();
    let mut new: Vec<&[[f64; 3]]> = Vec::new();
    let mut same: Vec<&[[f64; 3]]> = Vec::new();
    for (i, f) in faces.iter().enumerate() {
        if f.took.is_none() {
            same.extend(f.pieces.iter().map(|p| p.polygon.as_slice()));
            continue;
        }
        let now: std::collections::HashSet<Vec<u64>> = f.pieces.iter().map(bits).collect();
        let was: std::collections::HashSet<Vec<u64>> = kept[i].iter().map(bits).collect();
        for p in &kept[i] {
            if !now.contains(&bits(p)) {
                gone.push(&p.polygon);
            }
        }
        for p in f.pieces {
            if was.contains(&bits(p)) {
                same.push(&p.polygon);
            } else {
                new.push(&p.polygon);
            }
        }
    }
    // What of the faces lies near what it took: within
    // the box of what cut them.
    let reach = lost.unwrap_or_default();
    let over: Vec<&[[f64; 3]]> = same
        .into_iter()
        .filter(|p| {
            let m = plan_box(p);
            !(m[0] > reach[2] + LOST_NEAR
                || reach[0] > m[2] + LOST_NEAR
                || m[1] > reach[3] + LOST_NEAR
                || reach[1] > m[3] + LOST_NEAR)
        })
        .collect();
    // A face that lies below the roof the dormer took (under
    // an overhang there, of its building or of another) was
    // not seen from above and covers nothing of what the
    // dormer took (MODEL-020): of each face left there, the
    // part below a piece the dormer took is in its
    // footprint, unless another face left there lies over
    // it. Decided point by point, by where the planes pass
    // each other (decided by a piece's middle against the
    // host plane, a piece of a lower building hidden under
    // the roof there and in the open beyond counted whole,
    // or not at all, as the join had cut it).
    //
    // The pieces before and after the cut share their sides only up to rounding:
    // made seamless first, and again after each step of the clipper, which
    // rounds to a grid; or slits stay along those sides that run round a piece
    // the dormer left, and the clipper takes seconds (INP-004).
    let [gone, new, over] = seamless([gone, new, over]);
    let (gone, new, over) = (as_slices(&gone), as_slices(&new), as_slices(&over));
    let left: Vec<&[[f64; 3]]> = new.iter().chain(&over).copied().collect();
    let hidden: Vec<(usize, geo::MultiPolygon<f64>)> = (left.iter().enumerate())
        .map(|(i, p)| (i, hidden_under(p, &gone)))
        .filter(|(_, h)| !h.0.is_empty())
        .collect();
    // Each in one overlay, so that every corner is rounded to one grid: a union
    // built up one piece at a time rounds each step to a grid of its own.
    let mut lost = plan_overlay(gone.iter().copied(), left.iter().copied());
    if !hidden.is_empty() {
        let mut seen = Vec::new();
        for (i, p) in left.iter().enumerate() {
            let plan = plan_overlay(std::iter::once(*p), std::iter::empty());
            match hidden.iter().find(|(k, _)| *k == i) {
                Some((_, h)) => {
                    let [plan, h] = seamless_plans([plan, h.clone()]);
                    seen.extend(clip::overlay(&plan, &h).0);
                }
                None => seen.extend(plan.0),
            }
        }
        let all = hidden.into_iter().flat_map(|(_, h)| h.0).collect();
        let [all, seen] = seamless_plans([all, seen].map(geo::MultiPolygon::new));
        let [was, hidden] = seamless_plans([lost, clip::overlay(&all, &seen)]);
        lost = clip::union(&was, &hidden);
    }
    let corners: Vec<Point2> = gone
        .iter()
        .chain(&new)
        .chain(&over)
        .flat_map(|p| p.iter().map(|q| Point2::new(q[0], q[1])))
        .collect();
    outlines_of(&lost, &corners)
}

/// The polygons of `v` as slices.
fn as_slices(v: &[Vec<[f64; 3]>]) -> Vec<&[[f64; 3]]> {
    v.iter().map(Vec::as_slice).collect()
}

/// The strips of MODEL-018 the dormers made, each booked with the last
/// dormer that cut near it.
fn dormer_strips(
    bare: &Joined,
    with_dormers: &Joined,
    dormer_took: &mut [(Shares, Option<[f64; 4]>)],
    n: usize,
) {
    // The steps cut the faces before the strips of MODEL-018 beside
    // lines closer than drawn: a strip the dormers made goes to the
    // last dormer that cut near it (the one with which it came), so
    // that the dormers' shares add up to what the faces lost.
    let (all, after) = (sums(bare, n), sums(with_dormers, n));
    let mut left: Shares = all
        .iter()
        .map(|(key, b)| {
            let a = after.get(key).copied().unwrap_or_default();
            (*key, (b.0 - a.0, b.1 - a.1))
        })
        .collect();
    for (took, _) in dormer_took.iter() {
        for (key, t) in took {
            if let Some(l) = left.get_mut(key) {
                l.0 -= t.0;
                l.1 -= t.1;
            }
        }
    }
    let bits = |s: &tectora_roof::Strip| {
        (
            s.part,
            s.face,
            s.outline
                .iter()
                .flat_map(|q| [q.x.to_bits(), q.y.to_bits()])
                .collect::<Vec<u64>>(),
        )
    };
    let had: std::collections::HashSet<_> = bare.strips.iter().map(bits).collect();
    for (&(part, face), &(area, plan)) in &left {
        crate::work::tick(1);
        if area.abs() <= OUTLINE_EPS && plan.abs() <= OUTLINE_EPS {
            continue;
        }
        crate::work::tick(with_dormers.strips.len() + dormer_took.len());
        // The last dormer that cut the face near each new strip.
        let near = |m: &[f64; 4], t: &[f64; 4]| {
            let by = tectora_roof::predicates::DRAWN_EPS + LOST_NEAR;
            !(m[0] > t[2] + by || t[0] > m[2] + by || m[1] > t[3] + by || t[1] > m[3] + by)
        };
        let cut_face = |k: &usize| {
            dormer_took[*k]
                .0
                .get(&(part, face))
                .is_some_and(|t| t.0 > 0.0)
        };
        let mut to: Vec<(usize, f64)> = Vec::new();
        for strip in with_dormers
            .strips
            .iter()
            .filter(|s| s.part == part && s.face == face && !had.contains(&bits(s)))
        {
            let m = strip.outline.iter().fold(
                [
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ],
                |m, q| [m[0].min(q.x), m[1].min(q.y), m[2].max(q.x), m[3].max(q.y)],
            );
            if let Some(k) = (0..dormer_took.len())
                .rev()
                .find(|k| dormer_took[*k].1.is_some_and(|t| near(&m, &t)))
            {
                to.push((k, strip.area));
            }
        }
        let weight: f64 = to.iter().map(|t| t.1).sum();
        if to.is_empty() || weight <= 0.0 {
            // No new strip there: the last dormer that cut the face.
            to = (0..dormer_took.len())
                .rev()
                .find(cut_face)
                .map(|k| (k, 1.0))
                .into_iter()
                .collect();
        }
        let weight: f64 = to.iter().map(|t| t.1).sum();
        for (k, w) in to {
            let t = dormer_took[k].0.entry((part, face)).or_default();
            t.0 += area * w / weight;
            t.1 += plan * w / weight;
        }
    }
}

// What each chimney and opening took off each face, of a building or
// of a dormer.
fn block_shares(joined: &Joined, with_dormers: &Joined, blocks: &[Block<'_>]) -> Vec<Shares> {
    let mut block_took: Vec<Shares> = vec![Shares::new(); blocks.len()];
    for t in &joined.taken {
        if let Some(took) = block_took.get_mut(t.block) {
            let s = took.entry((t.part, t.face)).or_default();
            s.0 += t.area;
            s.1 += t.plan_area;
        }
    }
    // What the faces lost to them beyond that: the strips of MODEL-018
    // beside lines of the objects closer than drawn to a line of the roof
    // (GEO-009). Each goes to the objects that took off that face, by what
    // they took, else to the objects near a new strip on it.
    let every = |j: &tectora_roof::Joined| -> Shares {
        let mut all = Shares::new();
        for p in &j.pieces {
            crate::work::tick(p.polygon.len());
            let plan: Vec<V2> = p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
            let s = all.entry((p.part, p.face)).or_default();
            s.0 += p.area;
            s.1 += tectora_roof::predicates::signed_area(&plan).abs();
        }
        all
    };
    let (before, after) = (every(with_dormers), every(joined));
    let span = |pts: &mut dyn Iterator<Item = V2>| {
        pts.fold(
            [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            |m, q| [m[0].min(q.x), m[1].min(q.y), m[2].max(q.x), m[3].max(q.y)],
        )
    };
    let block_box: Vec<[f64; 4]> = blocks
        .iter()
        .map(|b| span(&mut b.outline.iter().copied()))
        .collect();
    let near = |m: &[f64; 4], t: &[f64; 4]| {
        let by = tectora_roof::predicates::DRAWN_EPS + LOST_NEAR;
        !(m[0] > t[2] + by || t[0] > m[2] + by || m[1] > t[3] + by || t[1] > m[3] + by)
    };
    for (key, b) in &before {
        crate::work::tick(block_took.len() + 1);
        let a = after.get(key).copied().unwrap_or_default();
        let taken: (f64, f64) = block_took
            .iter()
            .filter_map(|t| t.get(key))
            .fold((0.0, 0.0), |s, t| (s.0 + t.0, s.1 + t.1));
        let (area, plan) = (b.0 - a.0 - taken.0, b.1 - a.1 - taken.1);
        if area.abs() <= OUTLINE_EPS * (b.0.abs() + 1.0) {
            continue;
        }
        let mut to: Vec<(usize, f64)> = block_took
            .iter()
            .enumerate()
            .filter_map(|(k, t)| t.get(key).filter(|t| t.0 > 0.0).map(|t| (k, t.0)))
            .collect();
        if to.is_empty() {
            crate::work::tick(joined.strips.len() * (blocks.len() + 1));
            for strip in joined.strips.iter().filter(|s| (s.part, s.face) == *key) {
                let m = span(&mut strip.outline.iter().copied());
                if let Some(k) = (0..blocks.len()).find(|&k| near(&m, &block_box[k])) {
                    to.push((k, strip.area.max(OUTLINE_EPS)));
                }
            }
        }
        let weight: f64 = to.iter().map(|t| t.1).sum();
        if weight <= 0.0 {
            continue;
        }
        for (k, w) in to {
            let t = block_took[k].entry(*key).or_default();
            t.0 += area * w / weight;
            t.1 += plan * w / weight;
        }
    }
    block_took
}

/// Books what each chimney and opening took.
fn book_blocks(
    out: &mut [RoofGeometry],
    blocks: &[Block<'_>],
    block_took: &[Shares],
    dormer_hosts: &[Host],
    n: usize,
) {
    for (b, took) in blocks.iter().zip(block_took) {
        // What it took off a dormer's face is booked with the building the
        // dormer stands on (GEO-009).
        let mut by_part = Shares::new();
        for (&(part, face), t) in took {
            let key = match part.checked_sub(n) {
                Some(d) => (dormer_hosts[d].part, usize::MAX - d),
                None => (part, face),
            };
            let s = by_part.entry(key).or_default();
            s.0 += t.0;
            s.1 += t.1;
        }
        let kind = match b.kind {
            BlockKind::Chimney => OpeningKind::Chimney,
            BlockKind::Opening => OpeningKind::Hole,
        };
        book(out, kind, &by_part);
    }
}

// One face per plane of a building or a dormer: the pieces of each of
// its faces as one outline (more than one only where the join parts a
// face), from the roof before the objects that stand on it, so that
// the objects do not cut a face's outline and its
// `area` and `deducted` together are its outline's area (GEO-004).
/// Returns where each face of a building lies ([`Outlines`]).
fn face_outlines(
    s: &Scene<'_>,
    j: &Joins<'_>,
    out: &mut [RoofGeometry],
) -> Result<Outlines, OwnError> {
    let Scene {
        project,
        walls,
        roofs,
        dormers: ds,
    } = *s;
    let parts = &project.parts;
    let (dormer_roofs, dormer_hosts) = (&ds.roofs, &ds.hosts);
    let Joins {
        bare,
        with_dormers,
        joined,
        ..
    } = *j;
    let home = |part: usize| {
        part.checked_sub(parts.len())
            .map_or(part, |d| dormer_hosts[d].part)
    };
    let mut outlines = Outlines::default();
    // Every face with its place among its building's (GEO-011) and where
    // it is in `outlines`.
    let mut placed: Vec<(Place, (usize, usize), usize, RoofFace)> = Vec::new();
    for (source, dormer_faces) in [(bare, false), (with_dormers, true)] {
        let mut by_face: BTreeMap<(usize, usize), Vec<&tectora_roof::Piece>> = BTreeMap::new();
        for p in &source.pieces {
            if (p.part >= parts.len()) == dormer_faces {
                by_face.entry((p.part, p.face)).or_default().push(p);
            }
        }
        for (key, pieces) in by_face {
            let (part, face) = key;
            let (edge, slope, material) = match part.checked_sub(parts.len()) {
                Some(d) => {
                    let edges = &project.dormers[d].edges;
                    (
                        usize::MAX,
                        dormer_roofs[d].faces[face].slope,
                        // The dormer's roof belongs to its front wall, the
                        // middle one of its chain.
                        edges
                            .get(edges.len() / 2)
                            .map_or(crate::model::DEFAULT_MATERIAL, |e| e.material),
                    )
                }
                None => {
                    let f = &roofs[part].faces[face];
                    (f.wall, f.slope, crate::model::DEFAULT_MATERIAL)
                }
            };
            let mut list = Vec::new();
            for o in merged(&pieces) {
                // A face of the building: under the wall it rises from.
                let (edge, material, place) = match parts.get(part) {
                    Some(p) => {
                        let n = p.edges.len();
                        let (w, reversed) = &walls[part];
                        let k = wall_under(&roofs[part], w, edge, &o.polygon);
                        let e = if *reversed { n - 1 - k } else { k };
                        let segment = roofs[part].faces[face].segment;
                        let at = (w.get(k), *reversed);
                        let place = Place::of(None, e, segment, at, &o.polygon);
                        (e, p.edges[e].material, place)
                    }
                    None => {
                        // A dormer's chain is its walls in order, and it is
                        // never turned (`dormer_part`).
                        let d = part - parts.len();
                        let f = &dormer_roofs[d].faces[face];
                        let at = (ds.walls[d].get(f.wall), false);
                        let place = Place::of(Some(d), f.wall, f.segment, at, &o.polygon);
                        (edge, material, place)
                    }
                };
                placed.push((
                    place,
                    key,
                    list.len(),
                    RoofFace {
                        edge,
                        pitch_deg: (1.0 / slope).atan().to_degrees(),
                        polygon: o.polygon.clone(),
                        area: 0.0,
                        deducted: o.area,
                        material,
                    },
                ));
                list.push((o, 0));
            }
            outlines.0.insert(key, list);
        }
    }
    placed.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, key, i, f) in placed {
        let geo = &mut out[home(key.0)];
        if let Some(o) = outlines.0.get_mut(&key).and_then(|l| l.get_mut(i)) {
            o.1 = geo.faces.len();
        }
        geo.faces.push(f);
    }
    // What of each face the objects leave.
    for p in &joined.pieces {
        if let Some(d) = p.part.checked_sub(parts.len()) {
            // A dormer on one stretch of a wall with pitch breaks must
            // not run on over the next plane (MODEL-020).
            if let Some(([nx, ny, c], lo, hi)) = dormer_hosts[d].stretch
                && p.polygon.iter().any(|q| {
                    let v = nx * q[0] + ny * q[1] + c;
                    v < lo - STRETCH_EPS || v > hi + STRETCH_EPS
                })
            {
                return Err(OwnError::NotCovered(Gap::DormerOverBreak));
            }
        }
        let Some(face) = outlines.face_of(p) else {
            return Err(OwnError::NotCovered(Gap::PieceOfNoFace));
        };
        let geo = &mut out[home(p.part)];
        if let Some(f) = geo.faces.get_mut(face) {
            f.area += p.area;
            f.deducted -= p.area;
        }
    }
    // Rounding: a face that lost nothing has nothing deducted.
    for f in out.iter_mut().flat_map(|g| g.faces.iter_mut()) {
        if f.deducted.abs() <= OUTLINE_EPS * (f.area.abs() + 1.0) {
            f.deducted = 0.0;
        }
    }
    Ok(outlines)
}

/// The dormers' end lines: booked as named, the upright faces under the
/// raised ones, and the finding of a dormer whose end stands above the
/// roof under it (MODEL-018, MODEL-020).
fn dormer_ends(s: &Scene<'_>, j: &Joins<'_>, out: &mut [RoofGeometry]) {
    let Scene {
        project,
        dormers: ds,
        ..
    } = *s;
    let parts = &project.parts;
    let (dormer_parts, dormer_hosts) = (&ds.parts, &ds.hosts);
    let Joins {
        bare,
        with_dormers,
        joined,
        by_itself,
    } = *j;
    let home = |part: usize| {
        part.checked_sub(parts.len())
            .map_or(part, |d| dormer_hosts[d].part)
    };
    let (under, bare_under, solids) = roofs_under(parts.len(), ds, bare, with_dormers);
    // The corners of every dormer's closed walls, for its walls as seen
    // from a raised end of another.
    let corners: Vec<Vec<V2>> = dormer_parts
        .iter()
        .map(|(part, _)| {
            part.edges
                .iter()
                .map(|e| V2::new(e.start.x, e.start.y))
                .collect()
        })
        .collect();
    // How far above that roof each dormer's end lines rise, m.
    let mut raised_by = vec![0.0f64; project.dormers.len()];
    // A dormer's end lines on its host plane, whole: the join may part one
    // where other lines meet it, and the decisions below are taken for the
    // whole line, wherever the join parted it.
    let mut on_host: Vec<(usize, tectora_roof::Line)> = Vec::new();
    // The other lines, and then the dormers' end lines as named, by part
    // (and whether it is an end line), paired before they are booked.
    let mut rest: Vec<(usize, tectora_roof::Line, bool)> = Vec::new();
    let narrow = narrow_faces(ds, joined, parts.len());
    for l in &joined.lines {
        let ends_on_host = l.part.checked_sub(parts.len()).filter(|&d| {
            matches!(l.line.kind, K::Valley | K::Break | K::Gutter)
                && [l.line.a, l.line.b].iter().all(|q| {
                    let pl = dormer_hosts[d].plane;
                    (q[2] - pl[0] * q[0] - pl[1] * q[1] - pl[2]).abs() <= SNAP_EPS
                })
        });
        match ends_on_host {
            Some(d) => on_host.push((d, l.line.clone())),
            None => {
                let mut line = l.line.clone();
                // A ridge whose second face is not built is the highest
                // edge of the one face it has: a shed top (MODEL-020).
                if line.kind == K::Ridge
                    && narrow.iter().any(|(d, face, _)| {
                        parts.len() + d == l.part && by_face(face, line.a) && by_face(face, line.b)
                    })
                {
                    line.kind = K::ShedTop;
                }
                rest.push((l.part, line, false));
            }
        }
    }
    // The stretches of the dormers' ends that the finding names, with
    // their heights.
    let mut raised: Vec<(usize, Vec<Raised>)> = Vec::new();
    // The upright faces under them that stand more than `DRAWN_EPS` high:
    // part, end line and face.
    let mut faces_up: Vec<(usize, tectora_roof::Line, Vec<[f64; 3]>)> = Vec::new();
    let reach_of = face_reach((&under, &solids, &bare_under));
    for (d, line, of) in whole_lines(on_host) {
        let pieces = above_roof(
            &line,
            &of,
            parts.len() + d,
            (&under, &solids, &bare_under),
            &reach_of,
            &joined.pieces,
        );
        let home = dormer_hosts[d].part;
        for (line, gable, h, over) in pieces {
            // The finding is told and measured on the roof the end is
            // built over, where it stands above it over more than is
            // drawn: a stretch shorter than `DRAWN_EPS` is a stub of the
            // join, there in one pose and gone in another.
            if h > 0.0 && line.length() > DRAWN_EPS + SURFACE_EPS {
                raised_by[d] = raised_by[d].max(h);
                raised.push((d, over));
            }
            if h > 0.0 && matches!(line.kind, K::Eave | K::ShedTop) {
                // A level end on the wall of another dormer that stands
                // above it is an abutment there (MODEL-018).
                let walls: Vec<Wall3<'_>> = dormer_parts
                    .iter()
                    .enumerate()
                    .filter(|&(e, _)| e != d)
                    .filter_map(|(e, _)| {
                        let host = dormer_hosts.get(e)?;
                        Some((corners[e].as_slice(), host.plane, parts.len() + e))
                    })
                    .collect();
                for piece in on_walls(&line, &walls, &joined.pieces) {
                    rest.push((parts.len() + d, piece, true));
                }
            } else {
                rest.push((parts.len() + d, line.clone(), true));
            }
            if let Some(g) = gable {
                if h > DRAWN_EPS + SURFACE_EPS {
                    faces_up.push((parts.len() + d, line, g.clone()));
                }
                out[home].gables.push(g);
            }
        }
    }
    // Where nothing is built beside such an end (the face under the
    // dormer's face that is not built is inside its solid), the building's
    // face as drawn is the roof under it.
    let under_or_bare: Vec<Under<'_>> = under.iter().chain(&bare_under).cloned().collect();
    let reach_or_bare = if narrow.is_empty() {
        Vec::new()
    } else {
        face_reach((&under_or_bare, &solids, &bare_under))
    };
    narrow_raised(
        &narrow,
        (&under_or_bare, &solids, &bare_under),
        &reach_or_bare,
        parts.len(),
        &mut raised_by,
        &mut raised,
    );
    // A line of another part against the upright face under a raised end
    // (MODEL-018, MODEL-020).
    let rest = against_faces(rest, &faces_up);
    for (part, line) in facing_ends_as_gutters(rest, &joined.pieces) {
        out[home(part)].lines.push(line_out(&line));
    }
    share_raised(ds, by_itself, &raised, &mut raised_by);
    // A dormer whose end stands above the roof under it, closed with an
    // upright face (MODEL-020): the finding names it with the greatest
    // height of that end above the roof under it.
    for (d, &h) in raised_by.iter().enumerate() {
        if h > 0.0 {
            out[dormer_hosts[d].part].warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::DormerEndAboveRoof, h)
            });
        }
    }
}

/// The roof a dormer's line may lie above, the buildings' faces without
/// dormers, and every dormer's solid.
#[allow(clippy::type_complexity)]
fn roofs_under<'a>(
    n: usize,
    ds: &'a Dormers,
    bare: &'a Joined,
    with_dormers: &'a Joined,
) -> (Vec<Under<'a>>, Vec<Under<'a>>, Vec<Solid<'a>>) {
    let (dormer_parts, dormer_roofs, dormer_hosts) = (&ds.parts, &ds.roofs, &ds.hosts);
    // The roof a dormer's line may lie above: the roof as built, the
    // buildings' and the other dormers' faces where they are built (MODEL-020:
    // nothing is read inside another dormer's solid or in a slot taken out).
    let under: Vec<Under<'_>> = with_dormers
        .pieces
        .iter()
        .filter_map(|p| piece_plane(&p.polygon).map(|pl| (p.part, p.polygon.as_slice(), pl)))
        .collect();
    // Where nothing is built under a point: inside another dormer's solid
    // (within its walls, where its roof taken alone stands above its host)
    // the roof that dormer stands on, its host plane; elsewhere (a slot
    // taken out) the buildings' faces without dormers.
    let bare_under: Vec<Under<'_>> = bare
        .pieces
        .iter()
        .filter(|p| p.part < n)
        .filter_map(|p| piece_plane(&p.polygon).map(|pl| (p.part, p.polygon.as_slice(), pl)))
        .collect();
    let solids: Vec<Solid<'_>> = dormer_parts
        .iter()
        .zip(dormer_roofs)
        .zip(dormer_hosts)
        .enumerate()
        .map(|(d, (((part, _), roof), host))| {
            let walls: Vec<[f64; 3]> = part
                .edges
                .iter()
                .map(|e| [e.start.x, e.start.y, 0.0])
                .collect();
            (n + d, walls, roof, host.plane)
        })
        .collect();
    (under, bare_under, solids)
}

/// The faces of the dormers narrower than drawn between their end on the
/// host and their other sides (see [`Narrow`]).
fn narrow_faces(ds: &Dormers, joined: &Joined, houses: usize) -> Vec<Narrow> {
    let (dormer_roofs, dormer_hosts) = (&ds.roofs, &ds.hosts);
    dormer_roofs
        .iter()
        .zip(dormer_hosts)
        .enumerate()
        .flat_map(|(d, (roof, host))| {
            let pl = host.plane;
            let g = move |v: &[f64; 3]| v[2] - (pl[0] * v[0] + pl[1] * v[1] + pl[2]);
            roof.faces.iter().enumerate().filter_map(move |(fi, f)| {
                let ends = face_ends_on_host(&f.polygon, pl);
                // What of the face stands above the host lies within
                // `DRAWN_EPS` of its end in plan.
                let (a, b) = *ends.first()?;
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let n = dx.hypot(dy);
                let thin = ends.len() == 1
                    && n > DRAWN_EPS
                    && f.polygon.iter().filter(|v| g(v) > SNAP_EPS).all(|v| {
                        ((v[0] - a[0]) * dy - (v[1] - a[1]) * dx).abs() / n
                            <= DRAWN_EPS + SURFACE_EPS
                    });
                // Built, if at all, in slivers: less than a tenth of a
                // strip `DRAWN_EPS` wide along the end.
                let built: f64 = joined
                    .pieces
                    .iter()
                    .filter(|p| p.part == houses + d && p.face == fi)
                    .map(|p| p.area)
                    .sum();
                (thin && built <= 0.1 * DRAWN_EPS * n).then(|| (d, f.polygon.clone(), ends))
            })
        })
        .collect()
}

/// Within `DRAWN_EPS` of the face `face` in space.
fn by_face(face: &[[f64; 3]], v: [f64; 3]) -> bool {
    (0..face.len()).any(|i| {
        let (a, b) = (face[i], face[(i + 1) % face.len()]);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let n = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let k = if n > 0.0 {
            (((v[0] - a[0]) * d[0] + (v[1] - a[1]) * d[1] + (v[2] - a[2]) * d[2]) / n)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        let w = [
            a[0] + d[0] * k - v[0],
            a[1] + d[1] * k - v[1],
            a[2] + d[2] * k - v[2],
        ];
        w[0].hypot(w[1]).hypot(w[2]) <= DRAWN_EPS + SURFACE_EPS
    })
}

// The end of a face that is not built gives the finding as far as it
// stands above the roof; it is no line of its own.
fn narrow_raised(
    narrow: &[Narrow],
    roofs: Roofs<'_, '_>,
    reach_or_bare: &[[f64; 4]],
    n: usize,
    raised_by: &mut [f64],
    raised: &mut Vec<(usize, Vec<Raised>)>,
) {
    for (d, face, ends) in narrow {
        // The face beside the end is the face as drawn.
        let beside = [tectora_roof::Piece {
            part: n + d,
            face: usize::MAX,
            polygon: face.clone(),
            area: 0.0,
        }];
        for &(a, b) in ends {
            let line = tectora_roof::Line {
                kind: K::Valley,
                a,
                b,
                walls: [None, None],
            };
            let of = [line.clone()];
            let at = roofs;
            for (line, _, h, over) in above_roof(&line, &of, n + d, at, reach_or_bare, &beside) {
                if h > 0.0 && line.length() > DRAWN_EPS + SURFACE_EPS {
                    raised_by[*d] = raised_by[*d].max(h);
                    raised.push((*d, over));
                }
            }
        }
    }
}

// Two dormers in one surface share an end where both their faces end
// on it, and the join books it once, with one of them: the finding
// goes to each dormer (with roof) for the part its own end, the dormer
// taken alone above its own host, shares with the raised stretches
// (within `DRAWN_EPS` in plan and height, over more than `DRAWN_EPS`):
// the greatest height of the end over that part (MODEL-020).
fn share_raised(
    ds: &Dormers,
    by_itself: &[(f64, f64)],
    raised: &[(usize, Vec<Raised>)],
    raised_by: &mut [f64],
) {
    let (dormer_roofs, dormer_hosts) = (&ds.roofs, &ds.hosts);
    let own_ends: Vec<Vec<([f64; 3], [f64; 3])>> = dormer_roofs
        .iter()
        .zip(dormer_hosts)
        .enumerate()
        .map(|(d, (roof, host))| {
            let with_roof = by_itself.get(d).is_some_and(|&(above, _)| above > ROOF_EPS);
            if with_roof {
                ends_on_host(roof, host.plane)
            } else {
                Vec::new()
            }
        })
        .collect();
    for (e, over) in raised {
        // The raised stretches of one end lie on one line: shared as a
        // whole line, so that how the end is parted (by the pose) does not
        // make a piece at a corner, within `DRAWN_EPS` of another line
        // over a centimetre, share it (harness 5654, turned).
        let Some(&(a0, b0, _, _)) = over.first() else {
            continue;
        };
        let dir = [b0[0] - a0[0], b0[1] - a0[1], b0[2] - a0[2]];
        let key = |v: [f64; 3]| {
            (v[0] - a0[0]) * dir[0] + (v[1] - a0[1]) * dir[1] + (v[2] - a0[2]) * dir[2]
        };
        let ends = over.iter().flat_map(|&(a, b, _, _)| [a, b]);
        let (Some(wa), Some(wb)) = (
            ends.clone().min_by(|x, y| key(*x).total_cmp(&key(*y))),
            ends.max_by(|x, y| key(*x).total_cmp(&key(*y))),
        ) else {
            continue;
        };
        let w = [wb[0] - wa[0], wb[1] - wa[1], wb[2] - wa[2]];
        let ww = w[0] * w[0] + w[1] * w[1] + w[2] * w[2];
        if ww.is_nan() || ww <= 0.0 {
            continue;
        }
        let along = |v: [f64; 3]| {
            ((v[0] - wa[0]) * w[0] + (v[1] - wa[1]) * w[1] + (v[2] - wa[2]) * w[2]) / ww
        };
        for (d, own) in own_ends.iter().enumerate() {
            if d == *e {
                continue;
            }
            crate::work::tick(own.len() * over.len());
            for &o in own {
                let Some((lo, hi)) = shared_stretch((wa, wb), o) else {
                    continue;
                };
                // The greatest height of the raised stretches over it.
                for &(a, b, ha, hb) in over {
                    let (sa, sb) = (along(a), along(b));
                    if (sb - sa).abs() <= 0.0 {
                        continue;
                    }
                    let (c0, c1) = (sa.min(sb).max(lo), sa.max(sb).min(hi));
                    if c0 > c1 {
                        continue;
                    }
                    let h = |c: f64| ha + (hb - ha) * (c - sa) / (sb - sa);
                    raised_by[d] = raised_by[d].max(h(c0)).max(h(c1));
                }
            }
        }
    }
}

// A dormer whose top stands above the highest point of its building's
// roof (without dormers), as the check of any roof tells it
// ([`WarningKind::DormerAboveRoof`]), by the dormer: its top taken alone,
// above its host, whatever other dormers leave of it.
fn dormers_above_roof(s: &Scene<'_>, j: &Joins<'_>, out: &mut [RoofGeometry]) {
    let project = s.project;
    let dormer_hosts = &s.dormers.hosts;
    let Joins {
        bare, by_itself, ..
    } = *j;
    let top = |pieces: &[tectora_roof::Piece], k: usize| {
        pieces
            .iter()
            .filter(|p| p.part == k)
            .flat_map(|p| p.polygon.iter().map(|q| q[2]))
            .filter(|z| z.is_finite())
            .fold(f64::NEG_INFINITY, f64::max)
    };
    for d in 0..project.dormers.len() {
        let (Some(host), Some(&(_, high))) = (dormer_hosts.get(d), by_itself.get(d)) else {
            continue;
        };
        let above = high - top(&bare.pieces, host.part);
        if above.is_finite() && above > crate::check::DORMER_ABOVE_TOL + SURFACE_EPS {
            out[host.part].warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::DormerAboveRoof, above)
            });
        }
    }
}

/// What of the window `plan` of `size` m² lies on which pieces of the roof
/// seen `above`, where it is a dormer's: it lies wholly on its roof, by the
/// rule that makes it the dormer's for an edit (INP-005), or its corner does
/// and no face of the building holds it whole, `house` being what the face
/// under its corner holds of it. The face it is booked on comes first. `None`
/// where it is the building's (`buildings` of them).
fn on_a_dormer(
    above: &FromAbove<'_>,
    roof: &Joined,
    plan: &WindowPlan,
    (size, house): (f64, f64),
    buildings: usize,
) -> Option<Vec<(usize, f64)>> {
    let mut under = above.under_window(plan);
    let face = |i: usize| (roof.pieces[i].part, roof.pieces[i].face);
    // What each dormer holds of the window, by its faces.
    let mut of_dormer: BTreeMap<usize, BTreeMap<usize, f64>> = BTreeMap::new();
    for &(i, a) in &under {
        let (part, k) = face(i);
        if part >= buildings {
            *of_dormer.entry(part).or_default().entry(k).or_default() += a;
        }
    }
    let points = |c: Vec<V2>| -> Vec<Point2> { c.iter().map(|q| Point2::new(q.x, q.y)).collect() };
    let drawn = points(plan.corners());
    // Where no circle `DRAWN_EPS` across fits beside the holder, no more than
    // a strip that wide round the window is off it.
    let round: f64 = (0..4).map(|i| drawn[i].distance(drawn[(i + 1) % 4])).sum();
    let all_but_a_strip = |held: f64| plan.in_plan(size - held) <= DRAWN_EPS * round;
    let wholly_on = |d: usize| {
        crate::work::tick(roof.pieces.len());
        let its = (roof.pieces.iter().filter(|p| p.part == d))
            .map(|p| p.polygon.iter().map(|q| Point2::new(q[0], q[1])).collect());
        on_plans(&drawn, its.collect())
    };
    let wholly = (of_dormer.iter())
        .filter(|(_, faces)| all_but_a_strip(faces.values().sum()))
        .map(|(&d, _)| d)
        .find(|&d| wholly_on(d));
    let corner = above.at_corner(plan, &under);
    let part = wholly.or_else(|| {
        let at = corner
            .map(|(k, _)| k)
            .filter(|k| of_dormer.contains_key(k))?;
        (!all_but_a_strip(house)).then_some(at)
    })?;
    let most = || {
        let faces = of_dormer.get(&part)?;
        let (k, _) = faces.iter().max_by(|a, b| a.1.total_cmp(b.1))?;
        Some((part, *k))
    };
    let booked = corner.filter(|(k, _)| *k == part).or_else(most);
    under.sort_by_key(|(i, _)| Some(face(*i)) != booked);
    Some(under)
}

// A roof window has one place in plan, laid along the eave of the house's
// face under it (MODEL-019, INP-005). One of the house takes off its face what
// of it lies on that face as it is without the dormers, chimneys and
// openings, whatever of them takes the roof there too (GEO-009); one on a
// dormer takes its share off every face it is seen over. No face loses more
// than it has (GEO-005).
fn windows(s: &Scene<'_>, j: &Joins<'_>, outlines: &Outlines, out: &mut [RoofGeometry]) {
    let (parts, dormer_hosts) = (&s.project.parts, &s.dormers.hosts);
    let home = |part: usize| {
        part.checked_sub(parts.len())
            .map_or(part, |d| dormer_hosts[d].part)
    };
    let any = !s.project.windows.is_empty() && !s.project.dormers.is_empty();
    let above = any.then(|| j.with_dormers.from_above());
    for (window, w) in s.project.windows.iter().enumerate() {
        let laid = |roof: &Joined| roof.window_plan(w.x, w.y, w.width, w.height);
        let (plan, on_house) = match laid(j.bare) {
            Some((plan, cut)) => (plan, Some(cut)),
            None => match above.as_ref().and_then(|_| laid(j.with_dormers)) {
                Some((plan, _)) => (plan, None),
                None => continue,
            },
        };
        let held = on_house.as_ref().map_or(0.0, |cut| cut.area);
        let on_dormer = above.as_ref().and_then(|a| {
            let areas = (w.width * w.height, held);
            on_a_dormer(a, j.with_dormers, &plan, areas, parts.len())
        });
        let dormers = on_dormer.is_some();
        let (roof, pieces) = match (on_dormer, on_house) {
            (Some(pieces), _) => (j.with_dormers, pieces),
            (None, Some(cut)) => (j.bare, cut.pieces),
            (None, None) => continue,
        };
        let Some(host) = pieces.first().map(|&(i, _)| home(roof.pieces[i].part)) else {
            continue;
        };
        let geo = &mut out[host];
        // The pieces may lie in several faces of one plane.
        let (mut first, mut area, mut short) = (None, 0.0, Vec::new());
        let mut counted = 0.0;
        for (piece, share) in pieces {
            let piece = &roof.pieces[piece];
            let Some(face) = outlines.face_of(piece).filter(|_| home(piece.part) == host) else {
                continue;
            };
            let booked = *first.get_or_insert(face);
            let taken = share.min(geo.faces[face].area.max(0.0));
            geo.faces[face].area -= taken;
            geo.faces[face].deducted += taken;
            area += taken;
            // On a dormer a window belongs to all its faces, on the house to
            // the one it is booked on (GEO-005).
            if dormers || face == booked {
                counted += taken;
            }
            if share > taken {
                short.push((face, share - taken));
            }
        }
        let Some(first) = first else {
            continue;
        };
        // A dormer's face has a slope of its own, the window is laid on the
        // house's.
        let plan_area = if dormers {
            plan.in_plan(area)
        } else {
            area * geo.faces[first].pitch_deg.to_radians().cos().max(0.0)
        };
        geo.openings.push(Opening {
            kind: OpeningKind::Window,
            area,
            plan_area,
        });
        geo.window_cuts.push(WindowCut {
            window,
            face: first,
            width: w.width,
            height: w.height,
            taken: counted,
            lost: area,
            short,
        });
    }
}

/// The line an upright face stands on in plan: between its two corners
/// farthest apart.
fn foot(piece: &[[f64; 3]]) -> Option<geo::Line<f64>> {
    let at = |c: &[f64; 3]| geo::coord! { x: c[0], y: c[1] };
    let first = piece.first()?;
    let far = |from: [f64; 3]| {
        let d = |c: &&[f64; 3]| (c[0] - from[0]).hypot(c[1] - from[1]);
        piece.iter().max_by(|a, b| d(a).total_cmp(&d(b)))
    };
    let a = far(*first)?;
    Some(geo::Line::new(at(a), at(far(*a)?)))
}

// Clad gables (MODEL-022). What of one stays where another building
// or a dormer stands against it is not in the model yet (MODEL-015).
fn clad(s: &Scene<'_>, j: &Joins<'_>, out: &mut [RoofGeometry]) -> Result<(), OwnError> {
    let Scene {
        project,
        walls,
        roofs,
        ..
    } = *s;
    let parts = &project.parts;
    let joined = j.joined;
    let plan = |pts: Vec<Point2>| check::to_geo(&pts);
    let outlines: Vec<geo::Polygon<f64>> = roofs
        .iter()
        .map(|r| plan(r.outline.iter().map(|p| Point2::new(p.x, p.y)).collect()))
        .collect();
    // A dormer is where its pieces of the joined roof are.
    let dormers: Vec<geo::Polygon<f64>> = (joined.pieces.iter())
        .filter(|p| p.part >= parts.len())
        .map(|p| plan(p.polygon.iter().map(|c| Point2::new(c[0], c[1])).collect()))
        .collect();
    for (k, part) in parts.iter().enumerate() {
        let mut geo = RoofGeometry::default();
        let faces: Vec<Vec<[f64; 3]>> = roofs[k].faces.iter().map(|f| f.polygon.clone()).collect();
        clad_gables(part, &walls[k].0, walls[k].1, &faces, &mut geo);
        if geo.clad_faces.is_empty() {
            continue;
        }
        // The gable reaches another building's eave outline or a dormer, in
        // plan: told by the distance, so it does not depend on the pose
        // (MODEL-012).
        let met = geo.clad_faces.iter().find(|c| {
            (c.pieces.iter().filter_map(|piece| foot(piece))).any(|face| {
                (outlines.iter().enumerate())
                    .filter(|&(j, _)| j != k)
                    .map(|(_, o)| o)
                    .chain(&dormers)
                    .any(|o| Euclidean.distance(&face, o) <= DRAWN_EPS + SURFACE_EPS)
            })
        });
        if let Some(c) = met {
            return Err(OwnError::NotCovered(Gap::CladGable {
                part: k,
                edge: c.edge,
            }));
        }
        out[k].clad_area = geo.clad_area;
        out[k].clad_materials = geo.clad_materials;
        out[k].clad_faces = geo.clad_faces;
    }
    Ok(())
}

// The buildings joined with each other: one whose roof the join cut
// where the other stands (its roof alone loses plan there).
// Asked only of two buildings not yet named joined both ways whose
// boxes reach each other: what a roof lost lies in its box, so it
// shares nothing with an outline whose box lies apart from it
// (`boxes_apart`).
fn joined_with(s: &Scene<'_>, j: &Joins<'_>, out: &mut [RoofGeometry]) {
    let (parts, roofs, bare) = (&s.project.parts, s.roofs, j.bare);
    let outline: Vec<geo::MultiPolygon<f64>> = roofs
        .iter()
        .map(|r| {
            let pts: Vec<Point2> = r.outline.iter().map(|p| Point2::new(p.x, p.y)).collect();
            geo::MultiPolygon::new(vec![crate::check::to_geo(&pts)])
        })
        .collect();
    let outline_box: Vec<[f64; 4]> = roofs
        .iter()
        .map(|r| check::plan_box(r.outline.iter().map(|p| (p.x, p.y))))
        .collect();
    for k in 0..parts.len() {
        let faces_box = check::plan_box(
            roofs[k]
                .faces
                .iter()
                .flat_map(|f| f.polygon.iter())
                .map(|p| (p[0], p[1])),
        );
        let asked: Vec<usize> = (0..parts.len())
            .filter(|&j| j != k)
            .filter(|&j| !(out[k].joined_with.contains(&j) && out[j].joined_with.contains(&k)))
            .filter(|&j| !check::boxes_apart(&faces_box, &outline_box[j]))
            .collect();
        if asked.is_empty() {
            continue;
        }
        let alone = plan_union(roofs[k].faces.iter().map(|f| f.polygon.as_slice()));
        let left = plan_union(
            bare.pieces
                .iter()
                .filter(|p| p.part == k)
                .map(|p| p.polygon.as_slice()),
        );
        let lost = clip::difference(&alone, &left);
        if geo::Area::unsigned_area(&lost) <= JOIN_EPS {
            continue;
        }
        for j in asked {
            let shared = clip::intersection(&lost, &outline[j]);
            if geo::Area::unsigned_area(&shared) > JOIN_EPS {
                for (a, b) in [(k, j), (j, k)] {
                    if !out[a].joined_with.contains(&b) {
                        out[a].joined_with.push(b);
                    }
                }
            }
        }
    }
    for g in out.iter_mut() {
        g.joined_with.sort_unstable();
    }
}

/// The gables standing in 3D, of the buildings and of the dormers.
fn gables(s: &Scene<'_>, j: &Joins<'_>, out: &mut [RoofGeometry]) {
    let Scene {
        project,
        walls,
        roofs,
        dormers: ds,
    } = *s;
    let parts = &project.parts;
    let (dormer_parts, dormer_roofs, dormer_hosts) = (&ds.parts, &ds.roofs, &ds.hosts);
    let Joins {
        bare, with_dormers, ..
    } = *j;
    // The gables standing in 3D: each gable of a building alone, up to
    // the edges its building's faces in the joined roof have over it.
    for (k, part) in parts.iter().enumerate() {
        let n = part.edges.len();
        let edge_of = |w: usize| if walls[k].1 { n - 1 - w } else { w };
        let tops: Vec<&[[f64; 3]]> = bare
            .pieces
            .iter()
            .filter(|p| p.part == k)
            .map(|p| p.polygon.as_slice())
            .collect();
        for u in &roofs[k].uprights {
            let is_gable = u.wall.is_some_and(|w| {
                part.edges
                    .get(edge_of(w))
                    .is_some_and(|e| (e.pitch_deg - 90.0).abs() <= GABLE_EPS)
            });
            if is_gable {
                out[k].gables.extend(upright_under(&u.polygon, &tops));
            }
        }
    }
    // A dormer's gables, with the building it stands on: the gable that
    // closes its walls behind it lies under the roof and stands nowhere.
    for (d, ((part, reversed), roof)) in dormer_parts.iter().zip(dormer_roofs).enumerate() {
        let n = part.edges.len();
        let tops: Vec<&[[f64; 3]]> = with_dormers
            .pieces
            .iter()
            .filter(|p| p.part == parts.len() + d)
            .map(|p| p.polygon.as_slice())
            .collect();
        for u in &roof.uprights {
            let is_gable = u.wall.is_some_and(|w| {
                let e = if *reversed { n.wrapping_sub(1 + w) } else { w };
                part.edges
                    .get(e)
                    .is_some_and(|e| (e.pitch_deg - 90.0).abs() <= GABLE_EPS)
            });
            if is_gable {
                out[dormer_hosts[d].part]
                    .gables
                    .extend(upright_under(&u.polygon, &tops));
            }
        }
    }
}

/// The findings on walls without their overhang and on dormers beside
/// their building or without roof.
fn wall_and_dormer_findings(s: &Scene<'_>, j: &Joins<'_>, out: &mut [RoofGeometry]) {
    let Scene {
        project,
        walls,
        roofs,
        dormers: ds,
    } = *s;
    let parts = &project.parts;
    let (dormer_parts, dormer_roofs, dormer_hosts, dormer_beside) =
        (&ds.parts, &ds.roofs, &ds.hosts, &ds.beside);
    let by_itself = j.by_itself;
    // The walls taken without their overhang (MODEL-024): a building's
    // by their edges, a dormer's with the building it stands on, by the
    // dormer (its closed part numbers its walls otherwise than
    // `Dormer::edges`).
    for (k, part) in parts.iter().enumerate() {
        let notices = [left_out, layer_left_out].map(|f| f(part, walls[k].1, &roofs[k]));
        out[k].warnings.extend(notices.into_iter().flatten());
    }
    for (d, ((part, reversed), roof)) in dormer_parts.iter().zip(dormer_roofs).enumerate() {
        let notices = [left_out, layer_left_out].map(|f| f(part, *reversed, roof));
        let of_dormer = |w: RoofWarning| RoofWarning {
            dormer: Some(d),
            edges: Vec::new(),
            ..w
        };
        let notices = notices.into_iter().flatten().map(of_dormer);
        out[dormer_hosts[d].part].warnings.extend(notices);
    }
    // A dormer that stands partly beside its building has no roof there
    // (MODEL-020); the finding names it, with how wide that part is along
    // its front (a width, never a height: a kind of its own).
    for (d, &beside) in dormer_beside.iter().enumerate() {
        if beside > MARKER_EPS {
            out[dormer_hosts[d].part].warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::DormerBesideBuilding, beside)
            });
        }
    }
    // A dormer no part of which, taken alone, lies above the plane it
    // stands on has no roof and does not vanish silently: the finding
    // names it, with its width along its front. One that has roof
    // alone but lies wholly under later dormers is no such dormer:
    // its opening says what it took.
    for (d, dormer) in project.dormers.iter().enumerate() {
        let (Some(host), Some(&(above, _))) = (dormer_hosts.get(d), by_itself.get(d)) else {
            continue;
        };
        if above <= ROOF_EPS {
            let n = dormer.edges.len();
            let f = dormer.edges.get(1).map_or(dormer.end, |e| e.start);
            let l = dormer
                .edges
                .get(n.saturating_sub(1))
                .map_or(dormer.end, |e| e.start);
            out[host.part].warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::DormerWithoutRoof, f.distance(l))
            });
        }
    }
}
