//! The roof outside the walls built from its definition (`MODEL-017`,
//! overhang-build): inside the walls the walls' roof `W` (every wall
//! upright on its wall line up to its plane there), outside them the
//! candidate planes in front of each wall, round its outside corners and
//! in front of a neighbour where it is the lower plane, cut exactly by
//! rule 1 (eave order) and rule 2 (joined to its wall), as convex pieces.
//! The pieces are the unique fixpoint of the two rules or the roof is
//! refused by name.
//!
//! Every test is asked in a wall's own frame or between two planes, so no
//! start wall, wall order or hand enters: the order in which pieces are cut
//! changes how a region is cut into convex pieces, never its union.
//!
//! Only for the roofs of [`direct_scope`]; every other roof keeps the
//! construction of `roof_from`.

use super::{
    Face, Group, Line, LineKind, Part, Roof, RoofError, check, faces_of_plane, join_lines,
    lying_on, one_as_drawn, one_in_space, one_plane_at_points, recess_closed, share_a_side,
    share_more, swept, without_seams, without_stretch,
};
use crate::Refusal;
use crate::geom::boxes::{apart, boxed};
use crate::geom::lines::stretch;
use crate::geom::poly::{
    Plane, Poly, Tag, Where, area, clip, common, locate, triangles, without as cut_out,
};
use crate::geom::sets;
use crate::predicates::{
    AREA_EPS, BESIDE_EPS, DRAWN_EPS, LEVEL_ALONG, PARALLEL_EPS, POINT_EPS, SEAM_EPS, SQUARE_EPS,
    SURFACE_EPS, V2, flat, level, lower, same_direction, same_point, segment_distance, signed_area,
    square_as_drawn,
};
use crate::predicates::{BESIDE_EPS_SQ, BESIDE_EPS_X4, POINT_EPS_SQ, POINT_EPS_X4, POINT_EPS_X16};

mod bands;
mod bare;
mod carry;
mod caught;
mod cells;
mod fixpoint;
mod gables;
mod laid;
mod lines;
mod over;
mod passed;
mod scope;

pub(super) use bare::{named, whole};
pub(super) use carry::pieces_of;
pub(super) use scope::{closes_over_a_lower_roof, direct_scope, one_eave_height, out_of_scope};

use bands::*;
use bare::{Faced, front_left, in_outline, wide};
use carry::*;
use caught::*;
use cells::*;
use fixpoint::*;
use gables::*;
use laid::*;
use lines::*;
use over::*;
use passed::*;
use scope::*;

/// One convex piece outside the walls: group, segment, slope, plane, plan.
pub(super) type Piece = (usize, usize, f64, Plane, Poly);

/// Convex pieces that may lie over each other, as pieces that do not.
fn disjoint(pieces: &[&Poly]) -> Vec<Poly> {
    let mut out: Vec<Poly> = Vec::new();
    for x in pieces {
        let mut rest = vec![(*x).clone()];
        for d in &out {
            crate::work::tick(rest.len());
            rest = rest.iter().flat_map(|r| cut_out(r, d)).collect();
            if rest.is_empty() {
                break;
            }
        }
        out.extend(rest.into_iter().filter(|r| area(r) > POINT_EPS_SQ));
    }
    out
}

/// The mean of the corners of the convex `x`, a point inside it.
fn mean(x: &Poly) -> V2 {
    let sum = x.iter().fold(V2::new(0.0, 0.0), |m, (q, _)| m + *q);
    sum * (1.0 / x.len().max(1) as f64)
}

/// What to do with a roof the definition leaves undecided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Doubt {
    /// Refuse it, by name, as soon as that is known: nothing more of the
    /// roof is built, so that no failure of a figure that is never given
    /// stands in for the reason.
    Refuse,
    /// Build it all the same: figures to compare a roof of the sweeps with,
    /// never given themselves.
    Build,
}

impl Doubt {
    /// `why` the roof is undecided, if it is: refused with it, or passed over.
    fn known(self, why: Option<Refusal>) -> Result<(), RoofError> {
        match (self, why) {
            (Doubt::Refuse, Some(why)) => Err(RoofError::NotCovered(why)),
            _ => Ok(()),
        }
    }
}

/// The roof of an in-scope building from the definition; where the
/// definition leaves it undecided ([`undecided_here`]), as `doubt` says. Where
/// the planes that go on over the overhang of a wall whose own plane is no
/// roof leave the roof in more than one outline, that overhang is left out.
pub(super) fn roof_direct(
    groups: &[Group],
    lead: &[usize],
    doubt: Doubt,
) -> Result<Roof, RoofError> {
    match roof_with_strips(groups, lead, Strips::GoneOn, doubt) {
        Err(RoofError::NotCovered(Refusal::NotOutline)) => {
            roof_with_strips(groups, lead, Strips::LeftOut, doubt)
        }
        out => out,
    }
}

/// Where the walls' roof `w` yields to a band carried over it: under such a
/// band it stays where the band's eave is higher than its wall's (rule 1), and
/// is cut away elsewhere.
fn yielding(groups: &[Group], w: &Roof, carried: &[(Piece, f64)]) -> Result<Vec<Poly>, RoofError> {
    let below = below_faces(groups, w)?;
    let mut yields: Vec<Poly> = Vec::new();
    for ((_, _, _, _, x), oe) in carried {
        for (_, t, e, _) in &below {
            crate::work::tick(t.len());
            if lower(*e, *oe) {
                continue;
            }
            let y = common(x, t);
            if area(&y) > POINT_EPS_SQ {
                yields.push(y);
            }
        }
    }
    Ok(yields)
}

/// The faces of the walls' roof `w` less what `yields` to a band.
fn under_bands(w: &Roof, yields: &[Poly]) -> Result<Vec<Part>, RoofError> {
    let mut parts: Vec<Part> = Vec::new();
    for f in &w.faces {
        let Some(p) = Part::of(f, 0)? else { continue };
        let bb = boxed(&p.plan);
        if !yields
            .iter()
            .any(|y| !apart(&poly_bounds(std::slice::from_ref(y)), &bb, POINT_EPS))
        {
            parts.push(p);
            continue;
        }
        let mut rest = triangles(&p.plan, |_| Tag::Inner)?;
        for y in yields {
            crate::work::tick(rest.len());
            rest = rest.iter().flat_map(|r| cut_out(r, y)).collect();
        }
        rest.retain(|r| area(r) > POINT_EPS_SQ);
        parts.extend(rest.iter().map(|r| p.cut(r)));
    }
    Ok(parts)
}

/// [`roof_direct`] with the overhangs of walls whose own plane is no roof as
/// `strips` says.
fn roof_with_strips(
    groups: &[Group],
    lead: &[usize],
    strips: Strips,
    doubt: Doubt,
) -> Result<Roof, RoofError> {
    let (w, pieces, carried) = built(groups, lead, strips, doubt)?;
    let label = |g: usize| {
        w.lead
            .get(groups[g].lead)
            .copied()
            .unwrap_or(groups[g].lead)
    };
    // The eave outline is what the walls' roof and the pieces cover, the
    // bands carried on in front of a gable among them.
    let pts: Vec<V2> = groups.iter().map(|g| g.a).collect();
    crate::work::tick(carried.len() * pts.len());
    let in_front: Vec<&Poly> = carried
        .iter()
        .map(|((_, _, _, _, x), _)| x)
        .filter(|x| matches!(locate(&pts, mean(x)), Where::Outside))
        .collect();
    let apart_pieces = disjoint(
        &pieces
            .iter()
            .map(|p| &p.4)
            .chain(in_front)
            .collect::<Vec<_>>(),
    );
    let mut plans: Vec<Vec<V2>> = w
        .faces
        .iter()
        .map(|f| f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect())
        .collect();
    plans.extend(
        apart_pieces
            .iter()
            .map(|x| x.iter().map(|(q, _)| *q).collect::<Vec<V2>>()),
    );
    let outline = match crate::faces::union(&plans) {
        Some(mut rings) if rings.len() == 1 => rings.swap_remove(0),
        _ => return Err(RoofError::NotCovered(Refusal::NotOutline)),
    };
    let yields = yielding(groups, &w, &carried)?;
    let carried: Vec<Piece> = carried.into_iter().map(|(p, _)| p).collect();
    let twice = pieces.iter().map(|p| area(&p.4)).sum::<f64>()
        - apart_pieces.iter().map(area).sum::<f64>()
        + carried.iter().map(|p| area(&p.4)).sum::<f64>()
        - yields.iter().map(area).sum::<f64>();
    let n_carried = carried.len();
    let pieces: Vec<Piece> = pieces.into_iter().chain(carried).collect();
    let mut parts = under_bands(&w, &yields)?;
    let first_outside = parts.len();
    for (g, seg, slope, plane, x) in &pieces {
        parts.push(Part {
            wall: label(*g),
            segment: *seg,
            slope: *slope,
            plane: *plane,
            plan: x.iter().map(|(q, _)| *q).collect(),
            whole: None,
            layer: 1,
        });
    }
    let mut roof = Roof {
        outline,
        lead: w.lead.clone(),
        uprights: w.uprights.clone(),
        events: w.events,
        under_overhangs: twice,
        without_overhang: without_overhang(
            groups,
            &w,
            &pieces.iter().map(|p| p.4.clone()).collect::<Vec<_>>(),
        ),
        ..Roof::default()
    };
    // The pieces of one plane that lie side by side are one face.
    let mut cover = 0.0;
    let mut done = vec![false; parts.len()];
    for i in 0..parts.len() {
        crate::work::tick(parts.len());
        if done[i] {
            continue;
        }
        let same: Vec<usize> = (i..parts.len())
            .filter(|&j| {
                !done[j]
                    && parts[j].wall == parts[i].wall
                    && parts[j].segment == parts[i].segment
                    && one_plane_at_points(&parts[i].plane, &parts[j].plane, &parts[j].plan)
            })
            .collect();
        for &j in &same {
            done[j] = true;
            cover += signed_area(&parts[j].plan);
        }
        faces_of_plane(&parts, &same, &mut roof.faces);
    }
    let carried_plans: Vec<(Vec<V2>, Plane)> = parts[parts.len() - n_carried..]
        .iter()
        .map(|p| (p.plan.clone(), p.plane))
        .collect();
    roof.lines = lines(
        groups,
        &w,
        &yields,
        &parts[first_outside..],
        &carried_plans,
        &roof.faces,
    );
    // Before pieces of a line are joined, so that one named twice is whole, and
    // after, as the two faces of a seam cut it at other places.
    let once = once_each(std::mem::take(&mut roof.lines));
    roof.lines = once_each(continued(join_lines(once)));
    without_seams(&mut roof);
    check(roof, cover)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Poly {
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
            .iter()
            .map(|&(x, y)| (V2::new(x, y), Tag::Inner))
            .collect()
    }

    #[test]
    fn a_square_less_a_square_inside_it_is_its_frame_in_convex_pieces() {
        let flat = Plane {
            g: V2::new(0.0, 0.0),
            c: 0.0,
        };
        let up = Plane {
            g: V2::new(0.0, 0.0),
            c: 1.0,
        };
        let rest = less_where_above(
            vec![sq(0.0, 0.0, 3.0, 3.0)],
            &sq(1.0, 1.0, 2.0, 2.0),
            &up,
            &flat,
        );
        let a: f64 = rest.iter().map(area).sum();
        assert!((a - 8.0).abs() < 1e-9, "{a}");
        // Not above: nothing goes.
        let rest = less_where_above(
            vec![sq(0.0, 0.0, 3.0, 3.0)],
            &sq(1.0, 1.0, 2.0, 2.0),
            &flat,
            &up,
        );
        assert_eq!(rest.len(), 1);
    }

    #[test]
    fn a_frame_measures_along_and_inward_of_its_wall() {
        let g = Frame {
            a: V2::new(0.0, 0.0),
            u: V2::new(1.0, 0.0),
            n: V2::new(0.0, -1.0),
            len: 4.0,
        };
        let p = V2::new(1.0, -0.5);
        assert!((g.s(p) - 1.0).abs() < 1e-12 && (g.d(p) + 0.5).abs() < 1e-12);
        let r = g.rect(0.0, 4.0, -0.5, 0.0);
        assert!((area(&r) - 2.0).abs() < 1e-12, "{}", area(&r));
        assert!((area(&g.d_at_least(&r, -0.25)) - 1.0).abs() < 1e-12);
        assert!((area(&g.s_at_most(&r, 1.0)) - 0.5).abs() < 1e-12);
    }
}
