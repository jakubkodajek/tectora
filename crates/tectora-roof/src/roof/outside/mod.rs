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
    Face, Group, Line, LineKind, Part, Roof, RoofError, check, join_lines, joined_faces, lying_on,
    one_as_drawn, one_in_space, one_plane_at_points, share_a_side, side_by_side, swept,
    without_seams, without_stretch,
};
use crate::geom::boxes::{apart, boxed};
use crate::geom::lines::stretch;
use crate::geom::poly::{
    Plane, Poly, Tag, Where, area, clip, common, locate, triangles, without as cut_out,
};
use crate::geom::sets;
use crate::predicates::{
    AREA_EPS, BESIDE_EPS, DRAWN_EPS, PARALLEL_EPS, POINT_EPS, SEAM_EPS, SURFACE_EPS, V2, flat,
    same_direction, segment_distance, signed_area,
};
use crate::predicates::{BESIDE_EPS_SQ, BESIDE_EPS_X4, POINT_EPS_SQ, POINT_EPS_X4, POINT_EPS_X16};

mod carry;
mod cells;
mod fixpoint;
mod lines;
mod scope;

pub(super) use carry::pieces_of;
pub(super) use scope::{band_across_a_gable, direct_scope, out_of_scope};

use carry::*;
use cells::*;
use fixpoint::*;
use lines::*;
use scope::*;

/// The refusal of a roof whose two rules outside the walls have more than
/// one fixpoint (`MODEL-017`, D7).
pub(crate) const UNDECIDED: &str = "the roof outside the walls is not decided";
/// The refusal of a roof whose pieces outside the walls would need more
/// rounds or pieces than the construction allows (`MODEL-017`, D7).
pub(crate) const TOO_MANY: &str = "the roof outside the walls needs too many pieces";
/// The refusal of a roof whose pieces and walls are not its eave outline.
pub(crate) const NOT_OUTLINE: &str = "the roof outside the walls is not one outline";

/// One convex piece outside the walls: group, segment, slope, plane, plan.
pub(super) type Piece = (usize, usize, f64, Plane, Poly);

/// The refusal of a roof on which rule 2 leaves a piece of a declared
/// overhang without roof that rule 1 keeps (`MODEL-017`, undecided:
/// refused).
pub(crate) const LEFT_BARE: &str =
    "the roof outside the walls leaves a piece of an overhang without roof";
/// The refusal of a roof on which a plane is roofed outside the walls that
/// its walls carry nowhere, or a plane in front of a neighbour ends square
/// at the end of that neighbour's run with an upright step in the overhang
/// (`MODEL-017`, undecided: refused).
pub(crate) const NOT_CARRIED: &str =
    "the roof outside the walls has a plane its walls do not carry";

/// The refusal of a roof on which the faces continued in front of a gable
/// cross inside its Front or leave it through an end (`MODEL-017`, in
/// front of a gable: not decided).
pub(crate) const GABLE_UNDECIDED: &str = "the roof in front of a gable is not decided";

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

/// The roof of an in-scope building from the definition; where `guarded`,
/// refused by name where the definition leaves it undecided
/// ([`undecided_here`]).
pub(super) fn roof_direct(
    groups: &[Group],
    lead: &[usize],
    guarded: bool,
) -> Result<Roof, RoofError> {
    let (w, pieces, carried, held) = built(groups, lead)?;
    if let Some(why) = held.filter(|_| guarded) {
        return Err(RoofError::NotCovered(why));
    }
    let label = |g: usize| {
        w.lead
            .get(groups[g].lead)
            .copied()
            .unwrap_or(groups[g].lead)
    };
    // The eave outline is what the walls' roof and the pieces cover.
    let apart_pieces = disjoint(&pieces.iter().map(|p| &p.4).collect::<Vec<_>>());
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
        _ => return Err(RoofError::NotCovered(NOT_OUTLINE)),
    };
    // Under a carried band the walls' roof stays where the band's eave is
    // higher than its wall's (rule 1), and is cut away elsewhere.
    let below = below_faces(groups, &w)?;
    let mut yields: Vec<Poly> = Vec::new();
    for ((_, _, _, _, x), oe) in &carried {
        for (_, t, e, _) in &below {
            crate::work::tick(t.len());
            if *oe > e + DRAWN_EPS {
                continue;
            }
            let y = common(x, t);
            if area(&y) > POINT_EPS_SQ {
                yields.push(y);
            }
        }
    }
    let carried: Vec<Piece> = carried.into_iter().map(|(p, _)| p).collect();
    let twice = pieces.iter().map(|p| area(&p.4)).sum::<f64>()
        - apart_pieces.iter().map(area).sum::<f64>()
        + carried.iter().map(|p| area(&p.4)).sum::<f64>()
        - yields.iter().map(area).sum::<f64>();
    let n_carried = carried.len();
    let pieces: Vec<Piece> = pieces.into_iter().chain(carried).collect();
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
        // The face less what yields to a band carried over it.
        let mut rest = triangles(&p.plan, |_| Tag::Inner)?;
        for y in &yields {
            crate::work::tick(rest.len());
            rest = rest.iter().flat_map(|r| cut_out(r, y)).collect();
        }
        for r in rest {
            if area(&r) > POINT_EPS_SQ {
                parts.push(Part {
                    wall: p.wall,
                    segment: p.segment,
                    slope: p.slope,
                    plane: p.plane,
                    plan: r.iter().map(|(q, _)| *q).collect(),
                    whole: None,
                    layer: p.layer,
                });
            }
        }
    }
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
        without_overhang: without_overhang(groups, &w),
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
        let same: Vec<usize> = same
            .into_iter()
            .filter(|&j| {
                parts[j].whole.is_some() || signed_area(&parts[j].plan).abs() > BESIDE_EPS_SQ
            })
            .collect();
        for set in side_by_side(&parts, &same) {
            joined_faces(&parts, &set, &mut roof.faces);
        }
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
    roof.lines = once_each(continued(join_lines(std::mem::take(&mut roof.lines))));
    without_seams(&mut roof);
    check(roof, cover)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `roof()` builds from the definition only after the sweeps refused a
    /// roof for its geometry outside the walls (`MODEL-017`, first switch):
    /// a refusal for the work bound, for the self-check or for the input,
    /// and any other refusal by name, is the answer as it is.
    #[test]
    fn only_a_refusal_for_the_geometry_outside_the_walls_goes_to_the_definition() {
        use super::super::{ABOVE, BARE, ENDS, geometric};
        for s in [ABOVE, ENDS, BARE] {
            assert!(geometric(&RoofError::NotCovered(s)), "{s}");
        }
        for e in [
            RoofError::Budget,
            RoofError::Open,
            RoofError::NoPlanes,
            RoofError::NotFinite,
            RoofError::Courtyard,
            RoofError::Unsound {
                cover: 1.0,
                outline: 2.0,
            },
            RoofError::Input("not counter-clockwise"),
            RoofError::Internal("x"),
            RoofError::NotCovered(UNDECIDED),
            RoofError::NotCovered("a wall stands back beside a courtyard"),
        ] {
            assert!(!geometric(&e), "{e:?}");
        }
    }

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
