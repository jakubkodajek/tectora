//! The overhangs that reach over another part of the building across a
//! recess narrower than they are (MODEL-017).

use super::*;

/// Cuts every candidate of `cells` that reaches over a wall line into the
/// building in two: what lies outside the walls stays in its cell, and what
/// lies above the walls' roof `w` comes back as a candidate over that roof,
/// ending at the valley where it meets it. What lies below that roof is
/// inside the building and no candidate. The pieces over the walls' roof are
/// joined to their wall through the pieces outside (rule 2).
pub(super) fn over_walls_roof(
    groups: &[Group],
    w: &Roof,
    cells: &mut Vec<Cell>,
) -> Result<Vec<Cell>, RoofError> {
    let below = below_faces(groups, w)?;
    let boxes: Vec<[f64; 4]> = below
        .iter()
        .map(|(_, t, _, _)| poly_bounds(std::slice::from_ref(t)))
        .collect();
    let mut out = Vec::new();
    for c in cells.iter_mut() {
        let mut over: Vec<Poly> = Vec::new();
        let mut rest = std::mem::take(&mut c.pieces);
        for ((plane, t, _, _), bb) in below.iter().zip(&boxes) {
            if apart(&c.bbox, bb, POINT_EPS) {
                continue;
            }
            let mut left = Vec::with_capacity(rest.len());
            for x in rest {
                crate::work::tick(x.len());
                let both = common(&x, t);
                if area(&both) <= POINT_EPS_SQ {
                    left.push(x);
                    continue;
                }
                over.push(above(&both, &c.plane, plane));
                left.extend(cut_out(&x, t));
            }
            rest = left;
            if rest.len() + over.len() > MAX_PIECES {
                return Err(RoofError::NotCovered(Refusal::TooMany));
            }
        }
        rest.retain(|x| area(x) > POINT_EPS_SQ);
        over.retain(|x| area(x) > POINT_EPS_SQ);
        c.pieces = rest;
        if !over.is_empty() {
            out.push(Cell {
                kind: Kind::Carry,
                bbox: poly_bounds(&over),
                pieces: over,
                into: None,
                joined_to: Vec::new(),
                ..c.clone()
            });
        }
        if !c.pieces.is_empty() {
            c.bbox = poly_bounds(&c.pieces);
        }
    }
    cells.retain(|c| !c.pieces.is_empty());
    Ok(out)
}
