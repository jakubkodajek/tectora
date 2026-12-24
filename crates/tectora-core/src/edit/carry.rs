//! What a dormer takes along (`INP-005`): the chimneys, windows and openings
//! on its own roof stay where they are on the dormer when it is moved,
//! turned or copied, whichever edit did it. Without this the dormer's own
//! chimney would stand in its way.

use super::round_to;
use super::transform::{ItemKind, ItemRef, PlanMap, item_centre, transform_items_on};
use crate::check::same_place::Places;
use crate::geom::Point2;
use crate::model::{Dormer, Project};

/// Two dormers are one and the same moved when no corner is farther off, m:
/// corners are stored in millimetres, twice rounded here.
const FIT: f64 = 2e-3;

/// The angles a turn is looked for in, coarse to fine, degrees: corners in
/// millimetres do not say the angle exactly, and the user asked for a round
/// one.
const TURN_STEPS: [f64; 4] = [1.0, 0.1, 0.01, 0.001];

fn corners(d: &Dormer) -> Vec<Point2> {
    d.edges.iter().map(|e| e.start).chain([d.end]).collect()
}

/// The maps that take dormer `old` to where `new` stands, one after the
/// other: none when it stands where it stood or is no longer as wide.
fn motion(old: &Dormer, new: &Dormer) -> Vec<PlanMap> {
    let (a, b) = (corners(old), corners(new));
    if a.len() != b.len() || a == b {
        return Vec::new();
    }
    let shift = |a: Point2, b: Point2| PlanMap::Move {
        dx: b.x - a.x,
        dy: b.y - a.y,
    };
    let lands = |maps: &[PlanMap]| {
        (a.iter().zip(&b)).all(|(&p, q)| maps.iter().fold(p, |p, m| m.apply(p)).distance(*q) <= FIT)
    };
    let (Some(&a0), Some(&a1), Some(&b0), Some(&b1)) = (a.first(), a.last(), b.first(), b.last())
    else {
        return Vec::new();
    };
    let moved = vec![shift(a0, b0)];
    if lands(&moved) {
        return moved;
    }
    let mid = |a: Point2, b: Point2| Point2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let (from, to) = (mid(a0, a1), mid(b0, b1));
    let dir = |a: Point2, b: Point2| (b.y - a.y).atan2(b.x - a.x);
    let exact = (dir(b0, b1) - dir(a0, a1)).to_degrees();
    (TURN_STEPS.iter())
        .map(|step| (exact / step).round() * step)
        .chain([exact])
        .map(|deg| {
            let turn = PlanMap::Rotate { centre: from, deg };
            // Turned about its own middle it is not moved by the rounding.
            if from.distance(to) <= FIT {
                vec![turn]
            } else {
                vec![turn, shift(from, to)]
            }
        })
        .find(|maps| lands(maps))
        .unwrap_or_default()
}

/// Whether `p` has anything a dormer could carry.
pub fn has_objects(p: &Project) -> bool {
    !(p.chimneys.is_empty() && p.windows.is_empty() && p.roof_openings.is_empty())
}

/// Completes the edit from `before` to `after` that moved, turned or copied
/// dormers: `dormers` pairs each one's number before with its number after.
/// What lies on the own roof of a dormer (as the overlap rule tells it) and
/// is not `listed`, which the edit moved itself, stands on the dormer after
/// the edit as it did before; a copied dormer (another number) gets copies.
/// The tops of its chimneys rise with the dormer's eave. Returns the objects
/// moved and made, by their numbers after. Calculates the roof with each
/// dormer: an entry point runs it inside the work bound.
pub fn carry(
    before: &Project,
    after: &mut Project,
    dormers: &[(usize, usize)],
    listed: &[ItemRef],
) -> Vec<ItemRef> {
    if !has_objects(before) {
        return Vec::new();
    }
    let places = Places::new(before, crate::calc::current_engine());
    let mut out: Vec<ItemRef> = Vec::new();
    for &(from, to) in dormers {
        let (Some(old), Some(new)) = (before.dormers.get(from), after.dormers.get(to)) else {
            continue;
        };
        let maps = motion(old, new);
        let Some((first, rest)) = maps.split_first() else {
            continue;
        };
        let eave = |d: &Dormer| d.edges.first().map_or(0.0, |e| e.eave_height);
        let rise = eave(new) - eave(old);
        let copies = u32::from(from != to);
        let own: Vec<ItemRef> = (places.on_dormer(from).into_iter())
            .filter(|it| !listed.contains(it) && item_centre(after, *it).is_some())
            // On two dormers that share a place it goes with the first.
            .filter(|it| copies > 0 || !out.contains(it))
            .collect();
        // Every item exists and is listed once: no error to pass on.
        let Ok(made) = transform_items_on(after, &own, *first, copies, &[]) else {
            continue;
        };
        for m in rest {
            let _ = transform_items_on(after, &made, *m, 0, &[]);
        }
        for it in made.iter().filter(|it| it.kind == ItemKind::Chimney) {
            let c = &mut after.chimneys[it.index];
            c.height = round_to(c.height + rise, 3);
        }
        out.extend(made);
    }
    out
}
